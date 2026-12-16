//! A reader for the protobuf text format, enough for the cel-conformance suites: fields with scalar
//! or message values, `[type.url]` extension names, lists, comments and adjacent string literals.

/// A field value.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    /// A string literal, as bytes.
    Bytes(Vec<u8>),
    /// A number, an enum value or an identifier such as `true` or `inf`, as written.
    Word(String),
    /// A message.
    Msg(Msg),
    /// A list.
    List(Vec<Field>),
}

/// A message: its fields in order; a repeated field appears once per value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Msg(pub Vec<(String, Field)>);

impl Msg {
    /// The first value of `name`.
    pub fn get(&self, name: &str) -> Option<&Field> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// Every value of `name`, lists flattened.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Field> + 'a {
        self.0
            .iter()
            .filter(move |(k, _)| k == name)
            .flat_map(|(_, v)| match v {
                Field::List(items) => items.iter().collect::<Vec<_>>(),
                other => vec![other],
            })
    }

    /// The message value of `name`.
    pub fn msg(&self, name: &str) -> Option<&Msg> {
        match self.get(name)? {
            Field::Msg(m) => Some(m),
            _ => None,
        }
    }

    /// The string value of `name`.
    pub fn text(&self, name: &str) -> Option<String> {
        match self.get(name)? {
            Field::Bytes(b) => String::from_utf8(b.clone()).ok(),
            Field::Word(w) => Some(w.clone()),
            _ => None,
        }
    }

    /// Whether `name` is `true`.
    pub fn flag(&self, name: &str) -> bool {
        matches!(self.get(name), Some(Field::Word(w)) if w == "true")
    }
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() {
            match self.s[self.i] {
                b' ' | b'\t' | b'\n' | b'\r' => self.i += 1,
                b'#' => {
                    while self.i < self.s.len() && self.s[self.i] != b'\n' {
                        self.i += 1;
                    }
                }
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip();
        self.s.get(self.i).copied()
    }

    fn err<T>(&self, what: &str) -> Result<T, String> {
        let line = 1 + self.s[..self.i.min(self.s.len())]
            .split(|&b| b == b'\n')
            .count()
            - 1;
        Err(format!("line {line}: {what}"))
    }

    fn name(&mut self) -> Result<String, String> {
        self.skip();
        if self.peek() == Some(b'[') {
            let start = self.i + 1;
            while self.i < self.s.len() && self.s[self.i] != b']' {
                self.i += 1;
            }
            let name = String::from_utf8_lossy(&self.s[start..self.i])
                .trim()
                .to_owned();
            self.i += 1;
            return Ok(format!("[{name}]"));
        }
        self.word()
    }

    fn word(&mut self) -> Result<String, String> {
        self.skip();
        let start = self.i;
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_alphanumeric() || b"_.-+".contains(&self.s[self.i]))
        {
            self.i += 1;
        }
        if start == self.i {
            return self.err("a name or a value");
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }

    fn string(&mut self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        while let Some(q @ (b'"' | b'\'')) = self.peek() {
            self.i += 1;
            loop {
                let Some(&c) = self.s.get(self.i) else {
                    return self.err("an unterminated string");
                };
                self.i += 1;
                if c == q {
                    break;
                }
                if c != b'\\' {
                    out.push(c);
                    continue;
                }
                let Some(&e) = self.s.get(self.i) else {
                    return self.err("an escape");
                };
                self.i += 1;
                match e {
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    b'r' => out.push(b'\r'),
                    b'a' => out.push(7),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'v' => out.push(11),
                    b'0'..=b'7' => {
                        let mut v = u32::from(e - b'0');
                        for _ in 0..2 {
                            match self.s.get(self.i) {
                                Some(&d @ b'0'..=b'7') => {
                                    v = v * 8 + u32::from(d - b'0');
                                    self.i += 1;
                                }
                                _ => break,
                            }
                        }
                        out.push(u8::try_from(v & 0xff).unwrap_or(0));
                    }
                    b'x' | b'X' => {
                        let mut v = 0u32;
                        for _ in 0..2 {
                            match self.s.get(self.i).and_then(|d| (*d as char).to_digit(16)) {
                                Some(d) => {
                                    v = v * 16 + d;
                                    self.i += 1;
                                }
                                None => break,
                            }
                        }
                        out.push(u8::try_from(v).unwrap_or(0));
                    }
                    b'u' | b'U' => {
                        let n = if e == b'u' { 4 } else { 8 };
                        let hex = String::from_utf8_lossy(&self.s[self.i..self.i + n]).into_owned();
                        self.i += n;
                        let c = u32::from_str_radix(&hex, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .unwrap_or('\u{fffd}');
                        let mut buf = [0; 4];
                        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                    }
                    other => out.push(other),
                }
            }
        }
        Ok(out)
    }

    fn value(&mut self) -> Result<Field, String> {
        match self.peek() {
            Some(b'{' | b'<') => Ok(Field::Msg(self.message()?)),
            Some(b'"' | b'\'') => Ok(Field::Bytes(self.string()?)),
            Some(b'[') => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    if self.peek() == Some(b']') {
                        self.i += 1;
                        break;
                    }
                    items.push(self.value()?);
                    if self.peek() == Some(b',') {
                        self.i += 1;
                    }
                }
                Ok(Field::List(items))
            }
            _ => Ok(Field::Word(self.word()?)),
        }
    }

    fn message(&mut self) -> Result<Msg, String> {
        let close = match self.peek() {
            Some(b'{') => b'}',
            Some(b'<') => b'>',
            _ => return self.err("`{`"),
        };
        self.i += 1;
        let mut msg = Msg::default();
        loop {
            match self.peek() {
                Some(c) if c == close => {
                    self.i += 1;
                    return Ok(msg);
                }
                None => return self.err("the end of a message"),
                _ => msg.0.push(self.field()?),
            }
        }
    }

    fn field(&mut self) -> Result<(String, Field), String> {
        let name = self.name()?;
        if self.peek() == Some(b':') {
            self.i += 1;
        }
        let value = self.value()?;
        if matches!(self.peek(), Some(b',' | b';')) {
            self.i += 1;
        }
        Ok((name, value))
    }
}

/// Reads a whole file as a message.
pub fn parse(text: &str) -> Result<Msg, String> {
    let mut r = Reader {
        s: text.as_bytes(),
        i: 0,
    };
    let mut msg = Msg::default();
    while r.peek().is_some() {
        msg.0.push(r.field()?);
    }
    Ok(msg)
}
