namespace space {
class Shape {
    int area();
    int size() { return 1; }
};
}
template <typename T> using Alias = T;
template <typename T> concept Small = sizeof(T) < 4;
int space::Shape::area() { return 0; }
int &ref(int &x) { return x; }
bool operator==(const Shape &a, const Shape &b);
