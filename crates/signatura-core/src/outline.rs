//! Operaciones puras sobre el árbol del libro.
//!
//! Se mantienen separadas de la persistencia para poder probarlas sin tocar
//! disco y para que las reglas de anidación vivan en un único lugar.

use crate::error::{CoreError, Result};
use crate::model::{NodeKind, Outline, OutlineNode};

impl Outline {
    pub fn find(&self, id: &str) -> Option<&OutlineNode> {
        find_in(&self.nodes, id)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut OutlineNode> {
        find_in_mut(&mut self.nodes, id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.find(id).is_some()
    }

    /// Recorre el árbol en profundidad (orden de lectura).
    pub fn walk<'a>(&'a self, mut f: impl FnMut(&'a OutlineNode, usize, bool)) {
        fn rec<'a>(
            nodes: &'a [OutlineNode],
            depth: usize,
            parent_included: bool,
            f: &mut impl FnMut(&'a OutlineNode, usize, bool),
        ) {
            for node in nodes {
                let included = parent_included && node.include_in_export;
                f(node, depth, included);
                rec(&node.children, depth + 1, included, f);
            }
        }
        rec(&self.nodes, 0, true, &mut f);
    }

    /// Ids de todos los nodos que tienen documento en disco.
    pub fn doc_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        self.walk(|node, _, _| {
            if node.kind.has_document() {
                ids.push(node.id.clone());
            }
        });
        ids
    }

    /// Crea un nodo y devuelve su id.
    ///
    /// `index` es la posición final entre los hijos del padre (o en la raíz).
    /// Si es `None`, se elige una posición editorialmente razonable.
    pub fn create_node(
        &mut self,
        parent: Option<&str>,
        kind: NodeKind,
        title: impl Into<String>,
        index: Option<usize>,
    ) -> Result<String> {
        let parent_kind = match parent {
            Some(parent_id) => Some(
                self.find(parent_id)
                    .ok_or_else(|| CoreError::NotFound(format!("nodo padre {parent_id}")))?
                    .kind,
            ),
            None => None,
        };

        if !kind.allowed_under(parent_kind) {
            return Err(CoreError::Validation(format!(
                "{} no puede ir dentro de {}",
                kind.label(),
                parent_kind.map(NodeKind::label).unwrap_or("la raíz")
            )));
        }

        // Portada e índice son únicos: el índice es una tabla generada.
        if matches!(kind, NodeKind::Cover | NodeKind::Toc) {
            let mut exists = false;
            self.walk(|node, _, _| {
                if node.kind == kind {
                    exists = true;
                }
            });
            if exists {
                return Err(CoreError::Validation(format!(
                    "El libro ya tiene un elemento «{}»",
                    kind.label()
                )));
            }
        }

        let raw_title = title.into();
        let node = OutlineNode::new(kind, raw_title);
        let id = node.id.clone();

        match parent {
            Some(parent_id) => {
                let parent_node = self
                    .find_mut(parent_id)
                    .ok_or_else(|| CoreError::NotFound(format!("nodo padre {parent_id}")))?;
                let pos = index.unwrap_or(parent_node.children.len()).min(parent_node.children.len());
                parent_node.children.insert(pos, node);
            }
            None => {
                let pos = match index {
                    Some(i) => i.min(self.nodes.len()),
                    None if kind.is_front_matter() => front_matter_position(&self.nodes, kind),
                    None => self.nodes.len(),
                };
                self.nodes.insert(pos, node);
            }
        }

        Ok(id)
    }

    pub fn rename(&mut self, id: &str, title: impl Into<String>) -> Result<()> {
        let node = self
            .find_mut(id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?;
        node.title = title.into();
        Ok(())
    }

    pub fn set_notes(&mut self, id: &str, notes: impl Into<String>) -> Result<()> {
        let node = self
            .find_mut(id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?;
        node.notes = notes.into();
        Ok(())
    }

    pub fn set_include(&mut self, id: &str, include: bool) -> Result<()> {
        let node = self
            .find_mut(id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?;
        node.include_in_export = include;
        Ok(())
    }

    /// Elimina un nodo y toda su descendencia. Devuelve los ids con documento
    /// que la capa de persistencia debe borrar del disco.
    pub fn delete_node(&mut self, id: &str) -> Result<Vec<String>> {
        let removed = remove_in(&mut self.nodes, id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?;
        let mut doc_ids = Vec::new();
        collect_doc_ids(&removed, &mut doc_ids);
        Ok(doc_ids)
    }

    /// Mueve un nodo a la posición `index` dentro de `new_parent` (o la raíz).
    ///
    /// `index` se interpreta como la posición final una vez extraído el nodo.
    pub fn move_node(
        &mut self,
        id: &str,
        new_parent: Option<&str>,
        index: usize,
    ) -> Result<()> {
        let node = self
            .find(id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?
            .clone();

        // Todas las validaciones se hacen antes de extraer el nodo, de modo que
        // un movimiento inválido deja el árbol exactamente como estaba.
        let parent_kind = match new_parent {
            Some(parent_id) => {
                if parent_id == id || contains_id(&node, parent_id) {
                    return Err(CoreError::Validation(
                        "No se puede mover un elemento dentro de sí mismo".to_string(),
                    ));
                }
                Some(
                    self.find(parent_id)
                        .ok_or_else(|| CoreError::NotFound(format!("nodo destino {parent_id}")))?
                        .kind,
                )
            }
            None => None,
        };

        if !node.kind.allowed_under(parent_kind) {
            return Err(CoreError::Validation(format!(
                "{} no puede ir dentro de {}",
                node.kind.label(),
                parent_kind.map(NodeKind::label).unwrap_or("la raíz")
            )));
        }

        let removed = remove_in(&mut self.nodes, id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?;

        match new_parent {
            Some(parent_id) => {
                let parent = self
                    .find_mut(parent_id)
                    .ok_or_else(|| CoreError::NotFound(format!("nodo destino {parent_id}")))?;
                let pos = index.min(parent.children.len());
                parent.children.insert(pos, removed);
            }
            None => {
                let pos = index.min(self.nodes.len());
                self.nodes.insert(pos, removed);
            }
        }
        Ok(())
    }

    /// Referencia al nodo padre y al índice de un nodo (útil para la interfaz).
    pub fn parent_of(&self, id: &str) -> Option<(Option<&OutlineNode>, usize)> {
        fn rec<'a>(
            nodes: &'a [OutlineNode],
            parent: Option<&'a OutlineNode>,
            id: &str,
        ) -> Option<(Option<&'a OutlineNode>, usize)> {
            for (i, node) in nodes.iter().enumerate() {
                if node.id == id {
                    return Some((parent, i));
                }
                if let Some(found) = rec(&node.children, Some(node), id) {
                    return Some(found);
                }
            }
            None
        }
        rec(&self.nodes, None, id)
    }
}

fn front_matter_position(nodes: &[OutlineNode], kind: NodeKind) -> usize {
    if kind == NodeKind::Cover {
        return 0;
    }
    nodes
        .iter()
        .position(|node| node.kind.is_body() || node.kind == NodeKind::Appendix)
        .unwrap_or(nodes.len())
}

fn find_in<'a>(nodes: &'a [OutlineNode], id: &str) -> Option<&'a OutlineNode> {
    for node in nodes {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find_in(&node.children, id) {
            return Some(found);
        }
    }
    None
}

fn find_in_mut<'a>(nodes: &'a mut [OutlineNode], id: &str) -> Option<&'a mut OutlineNode> {
    for node in nodes {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find_in_mut(&mut node.children, id) {
            return Some(found);
        }
    }
    None
}

fn remove_in(nodes: &mut Vec<OutlineNode>, id: &str) -> Option<OutlineNode> {
    if let Some(pos) = nodes.iter().position(|node| node.id == id) {
        return Some(nodes.remove(pos));
    }
    for node in nodes.iter_mut() {
        if let Some(removed) = remove_in(&mut node.children, id) {
            return Some(removed);
        }
    }
    None
}

fn contains_id(node: &OutlineNode, id: &str) -> bool {
    node.children.iter().any(|child| child.id == id || contains_id(child, id))
}

fn collect_doc_ids(node: &OutlineNode, out: &mut Vec<String>) {
    if node.kind.has_document() {
        out.push(node.id.clone());
    }
    for child in &node.children {
        collect_doc_ids(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Outline {
        let mut o = Outline::default();
        let part = o.create_node(None, NodeKind::Part, "Primera parte", None).unwrap();
        let ch1 = o.create_node(Some(&part), NodeKind::Chapter, "Capítulo 1", None).unwrap();
        o.create_node(Some(&ch1), NodeKind::Scene, "", None).unwrap();
        let ch2 = o.create_node(Some(&part), NodeKind::Chapter, "Capítulo 2", None).unwrap();
        o.create_node(Some(&ch2), NodeKind::Scene, "", None).unwrap();
        o.create_node(None, NodeKind::Chapter, "Capítulo suelto", None).unwrap();
        o.create_node(None, NodeKind::Toc, "Índice", None).unwrap();
        let _ = ch2;
        o
    }

    #[test]
    fn las_escenas_vacias_tienen_titulo_visible() {
        let o = tree();
        let scene = o.nodes[1].children[0].children[0].clone();
        assert_eq!(scene.title, "");
        assert_eq!(scene.ui_title(), "Escena sin título");
    }

    #[test]
    fn respeta_las_reglas_de_anidacion() {
        let mut o = Outline::default();
        let ch = o.create_node(None, NodeKind::Chapter, "Capítulo", None).unwrap();
        let part = o.create_node(None, NodeKind::Part, "Parte", None).unwrap();

        assert!(o.create_node(Some(&ch), NodeKind::Part, "Parte inválida", None).is_err());
        assert!(o.create_node(Some(&part), NodeKind::Chapter, "Capítulo válido", None).is_ok());
        assert!(o.create_node(Some(&part), NodeKind::Toc, "Índice inválido", None).is_err());
        assert!(o.create_node(Some(&part), NodeKind::Part, "Parte anidada", None).is_err());
    }

    #[test]
    fn el_indice_se_inserta_antes_del_cuerpo() {
        let mut o = Outline::default();
        o.create_node(None, NodeKind::Chapter, "Capítulo 1", None).unwrap();
        let toc = o.create_node(None, NodeKind::Toc, "Índice", None).unwrap();
        assert_eq!(o.nodes[0].id, toc);
        assert_eq!(o.nodes[1].kind, NodeKind::Chapter);
    }

    #[test]
    fn portada_e_indice_son_unicos() {
        let mut o = Outline::default();
        o.create_node(None, NodeKind::Cover, "Portada", None).unwrap();
        assert!(o.create_node(None, NodeKind::Cover, "Otra portada", None).is_err());
    }

    #[test]
    fn mover_reordena_y_rechaza_ciclos() {
        let mut o = tree();
        let part_node = o.nodes.iter().find(|node| node.kind == NodeKind::Part).unwrap();
        let part = part_node.id.clone();
        let ch1 = part_node.children[0].id.clone();
        // Mover el capítulo 1 al final de la raíz.
        o.move_node(&ch1, None, o.nodes.len()).unwrap();
        assert_eq!(o.nodes.last().unwrap().id, ch1);
        // Mover la parte dentro de su antigua hija debe fallar y no perderla.
        let err = o.move_node(&part, Some(&ch1), 0);
        assert!(err.is_err());
        assert!(o.contains(&part), "la parte no debe desaparecer tras un movimiento inválido");
        // Mover una escena a otra parte del árbol sí funciona.
        let scene = o.find(&ch1).unwrap().children[0].id.clone();
        let part_now = o.find(&part).unwrap().id.clone();
        o.move_node(&scene, Some(&part_now), 0).unwrap();
        assert_eq!(o.find(&part).unwrap().children[0].id, scene);
    }

    #[test]
    fn eliminar_devuelve_los_documentos_de_toda_la_rama() {
        let mut o = tree();
        let part = o.nodes.iter().find(|node| node.kind == NodeKind::Part).unwrap().id.clone();
        let ids = o.delete_node(&part).unwrap();
        assert_eq!(ids.len(), 4); // 2 capítulos + 2 escenas
        assert!(!o.contains(&part));
    }
}
