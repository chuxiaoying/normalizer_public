record Point(int x) {
    Point(int x) {
        throw new IllegalArgumentException(this.x > 0 ? "positive" : "other");
    }
}

class Demo {
    static int run(int x) { return new Point(x).x(); }
}
