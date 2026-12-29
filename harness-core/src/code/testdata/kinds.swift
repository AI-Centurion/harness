let limit = 3
var count = 0

class Shape {
    var size = 1
    func area() -> Int { 0 }
}
struct Point {}
enum Color { case red }
actor Store {}
extension Shape {}
protocol Named { func name() -> String }
typealias Alias = Shape

func plain() {
    let local = 1
}
