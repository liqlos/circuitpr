/// Estimate stack space for recursive Rust syntax parsers and visitors.
/// Ignore literals and comments so their punctuation cannot hide nesting.
pub fn source_stack(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut frames = vec![0usize];
    let mut nesting = 0usize;
    let mut peak = 1usize;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if bytes[i..].starts_with(b"//") {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth != 0 {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if c == b'"' {
            i += 1;
            while i < bytes.len() {
                match bytes[i] {
                    b'\\' => i = (i + 2).min(bytes.len()),
                    b'"' => {
                        i += 1;
                        break;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }
        if c == b'\'' {
            // A character literal has one scalar or an escape before its
            // closing quote. A lifetime has no closing quote at this point.
            let start = i + 1;
            if start < bytes.len() {
                let mut end = start;
                if bytes[start] == b'\\' {
                    end += 1;
                    while end < bytes.len() && !matches!(bytes[end], b'\'' | b'\n') {
                        end += 1;
                    }
                } else if let Some(ch) = text[start..].chars().next() {
                    end += ch.len_utf8();
                }
                if bytes.get(end) == Some(&b'\'') {
                    i = end + 1;
                    continue;
                }
            }
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &bytes[start..i];
            if matches!(word, b"r" | b"br" | b"cr") {
                let mut quote = i;
                while bytes.get(quote) == Some(&b'#') {
                    quote += 1;
                }
                if bytes.get(quote) == Some(&b'"') {
                    let hashes = quote - i;
                    i = quote + 1;
                    while i < bytes.len() {
                        if bytes[i] == b'"'
                            && bytes
                                .get(i + 1..i + 1 + hashes)
                                .is_some_and(|suffix| suffix.iter().all(|b| *b == b'#'))
                        {
                            i += 1 + hashes;
                            break;
                        }
                        i += 1;
                    }
                    continue;
                }
            }
            if matches!(word, b"as" | b"else" | b"if" | b"match") {
                let frame = frames.last_mut().unwrap();
                *frame = frame.saturating_add(1);
                nesting = nesting.saturating_add(1);
            }
        } else {
            match c {
                b'(' | b'[' | b'{' => {
                    frames.push(0);
                    nesting = nesting.saturating_add(1);
                }
                b')' | b']' | b'}' if frames.len() > 1 => {
                    nesting = nesting.saturating_sub(frames.pop().unwrap().saturating_add(1));
                }
                b';' | b',' => {
                    let frame = frames.last_mut().unwrap();
                    nesting = nesting.saturating_sub(*frame);
                    *frame = 0;
                }
                b'+' | b'-' | b'*' | b'/' | b'%' | b'&' | b'|' | b'^' | b'!' | b'<' | b'>'
                | b'=' => {
                    let frame = frames.last_mut().unwrap();
                    *frame = frame.saturating_add(1);
                    nesting = nesting.saturating_add(1);
                }
                _ => {}
            }
            i += 1;
        }
        peak = peak.max(nesting);
    }
    peak.saturating_mul(64 * 1024).max(2 * 1024 * 1024)
}
