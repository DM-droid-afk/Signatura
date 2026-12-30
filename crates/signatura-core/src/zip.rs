//! Escritor ZIP mínimo, sin dependencias externas.
//!
//! Produce archivos ZIP con el método de almacenado (sin comprimir), suficiente
//! y válido para EPUB y DOCX. El EPUB exige además que `mimetype` sea la primer
//! entrada y vaya almacenada, que este constructor respeta si se añade primero.

/// CRC-32 (IEEE 802.3) necesario en las cabeceras ZIP.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Fecha/hora DOS fija y válida (2026-01-01 12:00:00).
const DOS_TIME: u16 = 12 << 11;
const DOS_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;

struct ZipEntry {
    name: Vec<u8>,
    data: Vec<u8>,
    offset: u32,
    crc: u32,
}

/// Constructor incremental de un archivo ZIP.
#[derive(Default)]
pub struct ZipBuilder {
    entries: Vec<ZipEntry>,
}

impl ZipBuilder {
    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Añade una entrada. El orden de llamada es el orden en el archivo.
    pub fn add(&mut self, name: &str, data: Vec<u8>) {
        self.entries.push(ZipEntry {
            name: name.as_bytes().to_vec(),
            data,
            offset: 0,
            crc: 0,
        });
    }

    /// Serializa el ZIP completo.
    pub fn finish(mut self) -> Vec<u8> {
        let mut out = Vec::new();

        // Cabeceras locales + datos.
        for entry in &mut self.entries {
            entry.offset = out.len() as u32;
            entry.crc = crc32(&entry.data);
            let size = entry.data.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes()); // firma local
            out.extend_from_slice(&20u16.to_le_bytes()); // versión necesaria
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // flags: nombre UTF-8
            out.extend_from_slice(&0u16.to_le_bytes()); // método: almacenar
            out.extend_from_slice(&DOS_TIME.to_le_bytes());
            out.extend_from_slice(&DOS_DATE.to_le_bytes());
            out.extend_from_slice(&entry.crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra
            out.extend_from_slice(&entry.name);
            out.extend_from_slice(&entry.data);
        }

        // Directorio central.
        let cd_offset = out.len() as u32;
        for entry in &self.entries {
            let size = entry.data.len() as u32;
            out.extend_from_slice(&0x0201_4b50u32.to_le_bytes()); // firma central
            out.extend_from_slice(&20u16.to_le_bytes()); // versión creada
            out.extend_from_slice(&20u16.to_le_bytes()); // versión necesaria
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // flags
            out.extend_from_slice(&0u16.to_le_bytes()); // método
            out.extend_from_slice(&DOS_TIME.to_le_bytes());
            out.extend_from_slice(&DOS_DATE.to_le_bytes());
            out.extend_from_slice(&entry.crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra
            out.extend_from_slice(&0u16.to_le_bytes()); // comentario
            out.extend_from_slice(&0u16.to_le_bytes()); // disco
            out.extend_from_slice(&0u16.to_le_bytes()); // attrs internos
            out.extend_from_slice(&0u32.to_le_bytes()); // attrs externos
            out.extend_from_slice(&entry.offset.to_le_bytes());
            out.extend_from_slice(&entry.name);
        }
        let cd_size = (out.len() - cd_offset as usize) as u32;

        // Registro final de directorio.
        let count = self.entries.len() as u16;
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes()); // firma EOCD
        out.extend_from_slice(&0u16.to_le_bytes()); // disco
        out.extend_from_slice(&0u16.to_le_bytes()); // disco con el directorio
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comentario
        out
    }
}

/// Lee el directorio central de un ZIP y devuelve los nombres de sus entradas.
/// Se usa en las pruebas para verificar la estructura producida.
pub fn list_entries(bytes: &[u8]) -> Vec<String> {
    // Buscar la firma del EOCD (los últimos 22+ bytes, sin comentario).
    let mut eocd: Option<usize> = None;
    if bytes.len() >= 22 {
        for start in (0..=(bytes.len() - 22)).rev() {
            if &bytes[start..start + 4] == &0x0605_4b50u32.to_le_bytes() {
                eocd = Some(start);
                break;
            }
        }
    }
    let Some(eocd) = eocd else { return Vec::new() };
    let count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset =
        u32::from_le_bytes([bytes[eocd + 16], bytes[eocd + 17], bytes[eocd + 18], bytes[eocd + 19]])
            as usize;
    let mut names = Vec::new();
    let mut pos = cd_offset;
    for _ in 0..count {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != &0x0201_4b50u32.to_le_bytes() {
            break;
        }
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let name_start = pos + 46;
        if let Ok(name) = std::str::from_utf8(&bytes[name_start..name_start + name_len]) {
            names.push(name.to_string());
        }
        pos += 46 + name_len + extra_len + comment_len;
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produce_un_zip_estructuralmente_valido() {
        let mut zip = ZipBuilder::new();
        zip.add("mimetype", b"application/epub+zip".to_vec());
        zip.add("hola.txt", b"contenido de prueba".to_vec());
        let bytes = zip.finish();

        // Firma local inicial y firma EOCD presente.
        assert_eq!(&bytes[0..4], &0x0403_4b50u32.to_le_bytes());
        assert!(bytes.windows(4).any(|w| w == 0x0605_4b50u32.to_le_bytes()));

        let entries = list_entries(&bytes);
        assert_eq!(entries, vec!["mimetype".to_string(), "hola.txt".to_string()]);
    }

    #[test]
    fn el_crc32_coincide_con_un_valor_conocido() {
        // CRC-32 de "123456789" es 0xCBF43926.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
