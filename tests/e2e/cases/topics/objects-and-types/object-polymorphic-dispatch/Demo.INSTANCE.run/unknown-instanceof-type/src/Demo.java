interface Shape { int area(); }

class Square implements Shape {
    int side;

    Square(int side) { this.side = side; }

    public int area() { return side * side; }
}

class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) {
        Shape s = new Square(x);
        return s instanceof Missing ? 1 : 0;
    }
}
