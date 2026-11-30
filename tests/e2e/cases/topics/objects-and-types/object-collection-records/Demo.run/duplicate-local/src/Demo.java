record Point(int x) {
    Point(int x) {
        int y = x;
        int y = x + 1;
        this.x = y;
    }
}

class Demo {
    static int run(int a) {
        Point p = new Point(a);
        return p.x();
    }
}
