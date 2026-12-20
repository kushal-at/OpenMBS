//! Additional open export formats: Wavefront OBJ, ASCII STL, embedded glTF 2.0,
//! PDF 1.4 engineering report, and OpenXML XLSX spreadsheet workbook.
//!
//! All exporters are pure Rust with zero external crate dependencies.

use openmbs_detailing::DetailModel;
use std::fmt::Write as _;

const BOX_FACES: [([usize; 4], [f32; 3]); 6] = [
    ([0, 3, 2, 1], [0.0, 0.0, -1.0]), // bottom (-Z)
    ([4, 5, 6, 7], [0.0, 0.0, 1.0]),  // top (+Z)
    ([0, 1, 5, 4], [0.0, -1.0, 0.0]), // front (-Y)
    ([2, 3, 7, 6], [0.0, 1.0, 0.0]),  // back (+Y)
    ([0, 4, 7, 3], [-1.0, 0.0, 0.0]), // left (-X)
    ([1, 2, 6, 5], [1.0, 0.0, 0.0]),  // right (+X)
];

fn box_corners(min: [f64; 3], max: [f64; 3]) -> [[f32; 3]; 8] {
    let x0 = min[0] as f32;
    let y0 = min[1] as f32;
    let z0 = min[2] as f32;
    let x1 = max[0] as f32;
    let y1 = max[1] as f32;
    let z1 = max[2] as f32;
    [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ]
}

fn sanitize_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Export the 3D structural `DetailModel` as a Wavefront `.obj` mesh (meters, Z-up).
pub fn export_obj(project_name: &str, detail: &DetailModel) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# OpenMBS Wavefront OBJ export");
    let _ = writeln!(
        out,
        "# Project: {}",
        project_name.replace(['\r', '\n'], " ")
    );
    let _ = writeln!(
        out,
        "# Parts: {} | Units: meters (Z-up)",
        detail.parts.len()
    );

    let mut v_offset = 1usize;
    for part in &detail.parts {
        let name = sanitize_name(&format!("{}_{}", part.piece_mark, part.occurrence_id));
        let _ = writeln!(out, "o {name}");
        for c in box_corners(part.bbox.min, part.bbox.max) {
            let _ = writeln!(out, "v {:.4} {:.4} {:.4}", c[0], c[1], c[2]);
        }
        for (q, _) in BOX_FACES {
            let a = v_offset + q[0];
            let b = v_offset + q[1];
            let c = v_offset + q[2];
            let d = v_offset + q[3];
            let _ = writeln!(out, "f {a} {b} {c}");
            let _ = writeln!(out, "f {a} {c} {d}");
        }
        v_offset += 8;
    }
    out
}

/// Export the 3D structural `DetailModel` as an ASCII `.stl` solid mesh (meters, Z-up).
pub fn export_stl(project_name: &str, detail: &DetailModel) -> String {
    let solid = sanitize_name(project_name);
    let mut out = String::new();
    let _ = writeln!(out, "solid {solid}");
    for part in &detail.parts {
        let corners = box_corners(part.bbox.min, part.bbox.max);
        for (q, n) in BOX_FACES {
            for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let _ = writeln!(out, "  facet normal {:.4} {:.4} {:.4}", n[0], n[1], n[2]);
                let _ = writeln!(out, "    outer loop");
                for idx in tri {
                    let v = corners[idx];
                    let _ = writeln!(out, "      vertex {:.4} {:.4} {:.4}", v[0], v[1], v[2]);
                }
                let _ = writeln!(out, "    endloop");
                let _ = writeln!(out, "  endfacet");
            }
        }
    }
    let _ = writeln!(out, "endsolid {solid}");
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Export the 3D structural `DetailModel` as a self-contained glTF 2.0 JSON file (`.gltf`).
pub fn export_gltf(project_name: &str, detail: &DetailModel) -> String {
    let mut positions: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];

    for part in &detail.parts {
        let base = (positions.len() / 3) as u32;
        for c in box_corners(part.bbox.min, part.bbox.max) {
            // Map Z-up engineering coordinates into glTF Y-up convention: (x, z, -y)
            let p = [c[0], c[2], -c[1]];
            for axis in 0..3 {
                min_p[axis] = min_p[axis].min(p[axis]);
                max_p[axis] = max_p[axis].max(p[axis]);
            }
            positions.extend_from_slice(&p);
        }
        for (q, _) in BOX_FACES {
            let a = base + q[0] as u32;
            let b = base + q[1] as u32;
            let c = base + q[2] as u32;
            let d = base + q[3] as u32;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }

    if positions.is_empty() {
        min_p = [0.0; 3];
        max_p = [0.0; 3];
    }

    let mut bin: Vec<u8> = Vec::with_capacity(positions.len() * 4 + indices.len() * 4);
    for p in &positions {
        bin.extend_from_slice(&p.to_le_bytes());
    }
    let pos_byte_len = bin.len();
    for idx in &indices {
        bin.extend_from_slice(&idx.to_le_bytes());
    }
    let idx_byte_len = bin.len() - pos_byte_len;
    let uri = format!(
        "data:application/octet-stream;base64,{}",
        base64_encode(&bin)
    );
    let safe_name = project_name.replace(['\\', '"', '\r', '\n'], " ");
    let vertex_count = positions.len() / 3;

    format!(
        concat!(
            "{{\n",
            "  \"asset\": {{ \"version\": \"2.0\", \"generator\": \"OpenMBS\" }},\n",
            "  \"scene\": 0,\n",
            "  \"scenes\": [{{ \"name\": \"{name}\", \"nodes\": [0] }}],\n",
            "  \"nodes\": [{{ \"name\": \"{name}\", \"mesh\": 0 }}],\n",
            "  \"materials\": [{{ \"name\": \"StructuralSteel\", \"pbrMetallicRoughness\": {{ \"baseColorFactor\": [0.36, 0.45, 0.56, 1.0], \"metallicFactor\": 0.75, \"roughnessFactor\": 0.42 }} }}],\n",
            "  \"meshes\": [{{ \"name\": \"BuildingStructure\", \"primitives\": [{{ \"attributes\": {{ \"POSITION\": 0 }}, \"indices\": 1, \"material\": 0 }}] }}],\n",
            "  \"buffers\": [{{ \"uri\": \"{uri}\", \"byteLength\": {total_len} }}],\n",
            "  \"bufferViews\": [\n",
            "    {{ \"buffer\": 0, \"byteOffset\": 0, \"byteLength\": {pos_len}, \"target\": 34962 }},\n",
            "    {{ \"buffer\": 0, \"byteOffset\": {pos_len}, \"byteLength\": {idx_len}, \"target\": 34963 }}\n",
            "  ],\n",
            "  \"accessors\": [\n",
            "    {{ \"bufferView\": 0, \"componentType\": 5126, \"count\": {vcount}, \"type\": \"VEC3\", \"min\": [{min0:.4}, {min1:.4}, {min2:.4}], \"max\": [{max0:.4}, {max1:.4}, {max2:.4}] }},\n",
            "    {{ \"bufferView\": 1, \"componentType\": 5125, \"count\": {icount}, \"type\": \"SCALAR\" }}\n",
            "  ]\n",
            "}}\n"
        ),
        name = safe_name,
        uri = uri,
        total_len = bin.len(),
        pos_len = pos_byte_len,
        idx_len = idx_byte_len,
        vcount = vertex_count,
        icount = indices.len(),
        min0 = min_p[0],
        min1 = min_p[1],
        min2 = min_p[2],
        max0 = max_p[0],
        max1 = max_p[1],
        max2 = max_p[2],
    )
}

fn pdf_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let c = if ch.is_ascii() && (ch >= ' ' || ch == '\t') {
            ch
        } else {
            '?'
        };
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(c),
        }
    }
    out
}

fn wrap_line(line: &str, max_chars: usize) -> Vec<String> {
    if line.len() <= max_chars {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < line.len() {
        let end = (start + max_chars).min(line.len());
        out.push(line[start..end].to_string());
        start = end;
    }
    out
}

/// Export a clean multi-page PDF 1.4 engineering report using standard Type1 Courier font.
pub fn export_pdf_report(title: &str, sections: &[(&str, &str)]) -> Vec<u8> {
    const LINES_PER_PAGE: usize = 62;
    const MAX_COLS: usize = 94;

    let mut all_lines: Vec<String> = Vec::new();
    all_lines.push(title.to_string());
    all_lines.push("=".repeat(MAX_COLS.min(title.len().max(40))));
    all_lines.push(String::new());
    for (heading, body) in sections {
        all_lines.push(format!("[ {heading} ]"));
        all_lines.push("-".repeat(MAX_COLS.min(heading.len() + 4)));
        for raw in body.lines() {
            all_lines.extend(wrap_line(raw, MAX_COLS));
        }
        all_lines.push(String::new());
    }

    let pages: Vec<&[String]> = all_lines.chunks(LINES_PER_PAGE).collect();
    let num_pages = pages.len().max(1);

    // Object numbering:
    // 1: Catalog
    // 2: Pages
    // 3: Font (Courier)
    // For each page i in 0..num_pages:
    //   page_obj = 4 + 2*i
    //   content_obj = 5 + 2*i
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets: Vec<usize> = vec![0]; // index 0 unused

    let mut push_obj = |id: usize, body: &[u8]| {
        debug_assert_eq!(offsets.len(), id);
        offsets.push(out.len());
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };

    push_obj(1, b"<< /Type /Catalog /Pages 2 0 R >>");

    let kids: String = (0..num_pages)
        .map(|i| format!("{} 0 R", 4 + 2 * i))
        .collect::<Vec<_>>()
        .join(" ");
    let pages_body = format!("<< /Type /Pages /Kids [ {kids} ] /Count {num_pages} >>");
    push_obj(2, pages_body.as_bytes());

    push_obj(3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>");

    for i in 0..num_pages {
        let page_id = 4 + 2 * i;
        let content_id = 5 + 2 * i;
        let page_body = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
        );
        push_obj(page_id, page_body.as_bytes());

        let mut stream = String::from("BT\n/F1 8.5 Tf\n36 756 Td\n11 TL\n");
        if let Some(lines) = pages.get(i) {
            for line in *lines {
                let _ = writeln!(stream, "({}) Tj T*", pdf_escape(line));
            }
        }
        let _ = writeln!(stream, "0 -8 Td (Page {} of {}) Tj", i + 1, num_pages);
        stream.push_str("ET\n");
        let content_body = format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream.len(),
            stream
        );
        push_obj(content_id, content_body.as_bytes());
    }

    let xref_offset = out.len();
    let total_objs = offsets.len();
    out.extend_from_slice(format!("xref\n0 {total_objs}\n").as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in offsets.iter().skip(1) {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c < ' ' && c != '\n' && c != '\r' && c != '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn col_letters(mut index: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push((b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    letters.into_iter().rev().collect()
}

fn build_worksheet_xml(rows: &[Vec<String>]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    for (r_idx, row) in rows.iter().enumerate() {
        let r_num = r_idx + 1;
        let _ = write!(xml, "<row r=\"{r_num}\">");
        for (c_idx, cell) in row.iter().enumerate() {
            let coord = format!("{}{}", col_letters(c_idx), r_num);
            if let Ok(num) = cell.trim().parse::<f64>()
                && num.is_finite()
                && !cell.trim().is_empty()
                && !(cell.trim().len() > 1
                    && cell.trim().starts_with('0')
                    && !cell.trim().starts_with("0."))
            {
                let _ = write!(xml, "<c r=\"{coord}\"><v>{num}</v></c>");
            } else {
                let _ = write!(
                    xml,
                    "<c r=\"{coord}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                    xml_escape(cell)
                );
            }
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData></worksheet>");
    xml
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Package named files into a valid uncompressed (STORE) ZIP archive.
fn build_zip_store(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        let local_offset = zip.len() as u32;

        // Local file header
        zip.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes()); // version needed
        zip.extend_from_slice(&0u16.to_le_bytes()); // flags
        zip.extend_from_slice(&0u16.to_le_bytes()); // compression = STORE
        zip.extend_from_slice(&0u16.to_le_bytes()); // mod time
        zip.extend_from_slice(&0u16.to_le_bytes()); // mod date
        zip.extend_from_slice(&crc.to_le_bytes());
        zip.extend_from_slice(&size.to_le_bytes());
        zip.extend_from_slice(&size.to_le_bytes());
        zip.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // extra len
        zip.extend_from_slice(name_bytes);
        zip.extend_from_slice(data);

        // Central directory entry
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // compression = STORE
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = zip.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    zip.extend_from_slice(&central);

    // End of central directory record
    zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&count.to_le_bytes());
    zip.extend_from_slice(&count.to_le_bytes());
    zip.extend_from_slice(&cd_size.to_le_bytes());
    zip.extend_from_slice(&cd_offset.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip
}

/// Export multi-sheet tabular data as an OpenXML `.xlsx` workbook.
pub fn export_xlsx_workbook(sheets: &[(&str, Vec<Vec<String>>)]) -> Vec<u8> {
    let mut sheet_overrides = String::new();
    let mut workbook_sheets = String::new();
    let mut workbook_rels = String::new();
    let mut sheet_files: Vec<(String, Vec<u8>)> = Vec::with_capacity(sheets.len());

    for (i, (name, rows)) in sheets.iter().enumerate() {
        let idx = i + 1;
        let safe_name: String = name
            .chars()
            .filter(|c| !matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
            .take(31)
            .collect();
        let _ = write!(
            sheet_overrides,
            "<Override PartName=\"/xl/worksheets/sheet{idx}.xml\" \
             ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        );
        let _ = write!(
            workbook_sheets,
            "<sheet name=\"{}\" sheetId=\"{idx}\" r:id=\"rId{idx}\"/>",
            xml_escape(&safe_name)
        );
        let _ = write!(
            workbook_rels,
            "<Relationship Id=\"rId{idx}\" \
             Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" \
             Target=\"worksheets/sheet{idx}.xml\"/>"
        );
        sheet_files.push((
            format!("xl/worksheets/sheet{idx}.xml"),
            build_worksheet_xml(rows).into_bytes(),
        ));
    }

    let content_types = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
         {sheet_overrides}</Types>"
    );
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
        </Relationships>";
    let workbook = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
         <sheets>{workbook_sheets}</sheets></workbook>"
    );
    let wb_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         {workbook_rels}</Relationships>"
    );

    let mut owned_entries: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), content_types.into_bytes()),
        ("_rels/.rels".into(), root_rels.as_bytes().to_vec()),
        ("xl/workbook.xml".into(), workbook.into_bytes()),
        ("xl/_rels/workbook.xml.rels".into(), wb_rels.into_bytes()),
    ];
    owned_entries.extend(sheet_files);

    let refs: Vec<(&str, &[u8])> = owned_entries
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_slice()))
        .collect();
    build_zip_store(&refs)
}
