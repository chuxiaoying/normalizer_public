record Point(int x) {
    Point(int x) {
        int y = Demo.f(x) > 0 ? x : 1;
        this.x = y;
    }
}

class Demo {
    static int f(int v) { return v; }

    static int run(int a) {
        Point p = new Point(a);
        return p.x();
    }
}
