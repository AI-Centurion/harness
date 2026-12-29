val limit = 3
var count = 0

class Shape {
    val size = 1
    fun area(): Int = 0
}

interface Named {
    fun name(): String
}

object Registry {}

typealias Alias = Shape
