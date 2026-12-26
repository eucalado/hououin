// leitor de JSON pequeno: o `amane` não deixa adicionar outras bibliotecas
#[derive(Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(text: &str) -> Option<Json> {
        let mut chars = text.chars().peekable();
        let value = value(&mut chars, 0)?;

        space(&mut chars);
        chars.next().is_none().then_some(value)
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.iter().find(|(name, _)| name == key).map(|f| &f.1),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&[Json]> {
        match self {
            Json::List(list) => Some(list),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Json::Number(number) => Some(*number),
            _ => None,
        }
    }

    pub fn is_true(&self) -> bool {
        *self == Json::Bool(true)
    }
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

fn space(chars: &mut Chars) {
    while chars.next_if(|c| c.is_ascii_whitespace()).is_some() {}
}

fn value(chars: &mut Chars, depth: u8) -> Option<Json> {
    space(chars);

    // limite para uma resposta estranha não estourar a pilha
    if depth > 32 {
        return None;
    }

    match *chars.peek()? {
        '"' => string(chars).map(Json::Text),
        open @ ('[' | '{') => {
            chars.next();

            let close = if open == '[' { ']' } else { '}' };
            let mut list = Vec::new();
            let mut fields = Vec::new();

            space(chars);

            if chars.next_if_eq(&close).is_none() {
                loop {
                    if open == '[' {
                        list.push(value(chars, depth + 1)?);
                    } else {
                        space(chars);
                        let key = string(chars)?;
                        space(chars);
                        chars.next_if_eq(&':')?;
                        fields.push((key, value(chars, depth + 1)?));
                    }

                    space(chars);

                    match chars.next()? {
                        ',' => continue,
                        c if c == close => break,
                        _ => return None,
                    }
                }
            }

            Some(if open == '[' {
                Json::List(list)
            } else {
                Json::Object(fields)
            })
        }
        _ => {
            let mut word = String::new();

            while let Some(c) = chars.next_if(|c| c.is_ascii_alphanumeric() || "+-.".contains(*c)) {
                word.push(c);
            }

            match word.as_str() {
                "null" => Some(Json::Null),
                "true" => Some(Json::Bool(true)),
                "false" => Some(Json::Bool(false)),
                number => number.parse().ok().map(Json::Number),
            }
        }
    }
}

fn string(chars: &mut Chars) -> Option<String> {
    chars.next_if_eq(&'"')?;

    // \u vem em UTF-16, então junta tudo assim e converte no fim
    let mut units: Vec<u16> = Vec::new();

    loop {
        let c = match chars.next()? {
            '"' => return Some(String::from_utf16_lossy(&units)),
            '\\' => match chars.next()? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'u' => {
                    let hex: String = (0..4).map(|_| chars.next()).collect::<Option<_>>()?;
                    units.push(u16::from_str_radix(&hex, 16).ok()?);
                    continue;
                }
                other => other,
            },
            other => other,
        };

        units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    }
}

// para montar pedidos: o texto entre aspas, com o que precisa de escape
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");

    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }

    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_escapes_and_nesting() {
        let json = Json::parse(r#"{"a":[1,true,null],"b":"café 🎵 \"x\""}"#).unwrap();

        assert_eq!(json.get("b").and_then(Json::text), Some("café 🎵 \"x\""));
        assert!(matches!(json.get("a"), Some(Json::List(list)) if list.len() == 3));
    }

    #[test]
    fn refuses_broken_input() {
        for text in ["", "{", "[1,]", "{\"a\" 1}", "1 2", "\"open"] {
            assert_eq!(Json::parse(text), None, "{text}");
        }
    }
}
