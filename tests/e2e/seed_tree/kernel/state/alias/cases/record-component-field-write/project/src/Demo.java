class Holder { int v; }

record Point(Holder h) {
    Point(Holder h) {
        h.v = 1;
        this.h = h;
    }
}

class Demo {
    static int run(int a) {
        Point p = new Point(new Holder());
        return p.h().v;
    }
}
