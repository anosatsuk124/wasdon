use anyhow::Result;

pub struct ParsedItem<Token, Buffer> {
    token: Result<Token>,
    to_consume: Option<Buffer>,
}

pub trait WasmBuffer<Token, Buffer> {
    fn parse(&self) -> ParsedItem<Token, Buffer>;
}

impl<Token, Buffer> Iterator for ParsedItem<Token, Buffer>
where
    Buffer: WasmBuffer<Token, Buffer>,
{
    type Item = ParsedItem<Token, Buffer>;
    fn next(&mut self) -> Option<Self::Item> {
        let parsed = &self;
        if parsed.token.is_ok() {
            return parsed.to_consume.as_ref().map(|v| v.parse());
        }
        None
    }
}
