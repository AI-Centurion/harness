//! Reads binary protobuf by field number. Which fields are strings, bytes or nested messages is up to the caller, as
//! the wire format does not say.

/// The fields of one binary protobuf message, in the order they came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fields(Vec<(u32, Raw)>);

#[derive(Clone, Debug, PartialEq)]
enum Raw {
    Number(u64),
    Bytes(Vec<u8>),
}

impl Fields {
    pub fn parse(mut bytes: &[u8]) -> Result<Fields, String> {
        let mut fields = Vec::new();
        while !bytes.is_empty() {
            let key = read_varint(&mut bytes)?;
            let number = u32::try_from(key >> 3).map_err(|_| "protobuf field number too large")?;
            let raw = match key & 7 {
                0 => Raw::Number(read_varint(&mut bytes)?),
                1 => Raw::Number(u64::from_le_bytes(
                    take(&mut bytes, 8)?.try_into().expect("8 bytes"),
                )),
                2 => {
                    let length = usize::try_from(read_varint(&mut bytes)?)
                        .map_err(|_| "protobuf length too large")?;
                    Raw::Bytes(take(&mut bytes, length)?.to_vec())
                }
                5 => Raw::Number(u64::from(u32::from_le_bytes(
                    take(&mut bytes, 4)?.try_into().expect("4 bytes"),
                ))),
                other => return Err(format!("protobuf wire type {other} is not supported")),
            };
            fields.push((number, raw));
        }
        Ok(Fields(fields))
    }

    fn last(&self, number: u32) -> Option<&Raw> {
        self.0
            .iter()
            .rev()
            .find(|(n, _)| *n == number)
            .map(|(_, raw)| raw)
    }

    pub fn has(&self, number: u32) -> bool {
        self.last(number).is_some()
    }

    pub fn int(&self, number: u32) -> i64 {
        match self.last(number) {
            Some(Raw::Number(n)) => *n as i64,
            _ => 0,
        }
    }

    pub fn boolean(&self, number: u32) -> bool {
        self.int(number) != 0
    }

    pub fn bytes(&self, number: u32) -> Vec<u8> {
        match self.last(number) {
            Some(Raw::Bytes(bytes)) => bytes.clone(),
            _ => Vec::new(),
        }
    }

    pub fn text(&self, number: u32) -> String {
        String::from_utf8_lossy(&self.bytes(number)).into_owned()
    }

    /// The nested message; empty when the field is absent or unreadable.
    pub fn message(&self, number: u32) -> Fields {
        Fields::parse(&self.bytes(number)).unwrap_or_default()
    }

    pub fn messages(&self, number: u32) -> Vec<Fields> {
        self.all_bytes(number)
            .iter()
            .filter_map(|bytes| Fields::parse(bytes).ok())
            .collect()
    }

    fn all_bytes(&self, number: u32) -> Vec<&[u8]> {
        self.0
            .iter()
            .filter(|(n, _)| *n == number)
            .filter_map(|(_, raw)| {
                if let Raw::Bytes(b) = raw {
                    Some(b.as_slice())
                } else {
                    None
                }
            })
            .collect()
    }
}

fn read_varint(bytes: &mut &[u8]) -> Result<u64, String> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first().ok_or("protobuf cut off in a number")?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Ok(value);
        }
    }
    Err("protobuf number too long".into())
}

fn take<'a>(bytes: &mut &'a [u8], length: usize) -> Result<&'a [u8], String> {
    if bytes.len() < length {
        return Err("protobuf cut off".into());
    }
    let (taken, rest) = bytes.split_at(length);
    *bytes = rest;
    Ok(taken)
}
