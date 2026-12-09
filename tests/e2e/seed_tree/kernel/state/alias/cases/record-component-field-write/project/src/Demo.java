class Holder { int v; }

record Point(Holder h) {
    Point(Holder h) {
        h.v = 1;
        this.h = h;
    }
}

class Demo {
    static int run(int a) {
        Holder original = new Holder();
        Point p = new Point(original);
        return p.h() == original ? original.v : 0;
    }
}
