//! Coincidencia de patrones glob estilo shell (`*`, `?`, `[...]`).

/// Devuelve `true` si `text` coincide con el patrón glob `pattern`.
/// `*` coincide con cualquier secuencia (incluidas `/`), como en `case` de bash.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    matches(&p, &t)
}

fn matches(p: &[char], t: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    match p[0] {
        '*' => {
            if matches(&p[1..], t) {
                return true;
            }
            !t.is_empty() && matches(p, &t[1..])
        }
        '?' => !t.is_empty() && matches(&p[1..], &t[1..]),
        '[' => {
            if t.is_empty() {
                return false;
            }
            if let Some((ok, rest)) = match_class(&p[1..], t[0]) {
                ok && matches(rest, &t[1..])
            } else {
                // '[' literal sin cierre
                t[0] == '[' && matches(&p[1..], &t[1..])
            }
        }
        c => !t.is_empty() && t[0] == c && matches(&p[1..], &t[1..]),
    }
}

/// Procesa una clase `[...]`; devuelve si el carácter encaja y el resto del patrón.
fn match_class(p: &[char], c: char) -> Option<(bool, &[char])> {
    let mut i = 0;
    let negate = matches!(p.first(), Some('!') | Some('^'));
    if negate {
        i += 1;
    }
    let mut matched = false;
    let mut first = true;
    while i < p.len() {
        if p[i] == ']' && !first {
            return Some((matched != negate, &p[i + 1..]));
        }
        first = false;
        if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
            if p[i] <= c && c <= p[i + 2] {
                matched = true;
            }
            i += 3;
        } else {
            if p[i] == c {
                matched = true;
            }
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::glob_match;

    #[test]
    fn basic() {
        assert!(glob_match("*.tmp", "a.tmp"));
        assert!(glob_match(".config/*", ".config/nvim/init.lua"));
        assert!(glob_match("?.txt", "a.txt"));
        assert!(!glob_match("?.txt", "ab.txt"));
        assert!(glob_match("[abc].txt", "b.txt"));
        assert!(!glob_match("[!abc].txt", "b.txt"));
        assert!(glob_match("[a-z]*", "hola"));
    }
}
