namespace Space {
    class Shape {
        Shape() {}
        int Area() { return 0; }
        int Size { get; }
    }
    struct Point {}
    interface INamed {}
    enum Color { Red }
    record Pair(int A);
    delegate int Callback(int n);
}
