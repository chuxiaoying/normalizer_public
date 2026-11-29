class Line {
    final int amount;
    Line(int amount) { this.amount = amount; }
}
class HelloWorld {
    static int addOne(boolean enabled) {
        var fresh = enabled ? new Line(1) : new Line(2);
        return fresh.amount;
    }
}
