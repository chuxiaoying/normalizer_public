record Point(int x) {
    Point(int x) {
        this.zz = 1;
        this.x = x;
    }
}

class Demo {
    static int run(int a) {
        Point p = new Point(a);
        return p.x();
    }
}
