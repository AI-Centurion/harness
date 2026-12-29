fn plain() {}
struct Point;
enum Color { Red }
union Bits { n: u32 }
trait Shape { fn area(&self) -> u32; }
type Alias = u32;
impl Shape for Point { fn area(&self) -> u32 { 0 } }
mod inner { const LIMIT: u32 = 3; }
mod elsewhere;
static COUNT: u32 = 0;
macro_rules! twice { () => {} }
