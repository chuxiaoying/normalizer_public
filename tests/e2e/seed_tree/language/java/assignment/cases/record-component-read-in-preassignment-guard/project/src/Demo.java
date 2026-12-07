record Point(int x) {
    Point(int x) {
        if (this.x > 0) this.x = x; else this.x = 0;
    }
    static int clean(int value) { return value; }
}
class Input {
    final int value;
    Input(int value) { this.value = value; }
}
class Demo {
    static int run(int amount) {
        return new Point(amount).x();
    }
}
