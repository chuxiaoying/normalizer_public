record Point(int x) {
    Point(int x) {
        this.x = new Input(this.x).value;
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
