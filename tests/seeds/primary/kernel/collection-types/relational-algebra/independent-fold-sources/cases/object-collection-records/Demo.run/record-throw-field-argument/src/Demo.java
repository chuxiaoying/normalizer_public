record Point(int x) {
    Point(int x) {
        throw new RuntimeException(this.x);
    }
}

class Demo {
    static int run(int a) {
        Point p = new Point(a);
        return p.x();
    }
}
