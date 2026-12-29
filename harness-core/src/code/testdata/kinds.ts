enum Color { Red }
type Alias = number;
function plain() {}
function* numbers() {}
declare function signature(): void;
abstract class Shape {
  abstract area(): number;
  size() { return 1; }
}
interface Named { name(): string; }
namespace Space {}
let counter = 0;
var old = 1;
export const LIMIT = 3;
const { a } = { a: 1 };
function outer() {
  const handler = function () {};
  const local = 1;
}
