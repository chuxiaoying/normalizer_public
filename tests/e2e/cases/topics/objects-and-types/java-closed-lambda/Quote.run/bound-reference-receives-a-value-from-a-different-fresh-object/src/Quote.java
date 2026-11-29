interface Reader {
    int get(int value);
}
class Offset {
    private final int value;
    Offset(int value) { this.value = value; }
    int add(int input) { return input + value; }
}
class Adjustment {
    private final int value;
    Adjustment(int value) { this.value = value; }
    int read() { return value + 2; }
}
class Quote {
    static int run(int input) {
        Offset offset = new Offset(7);
        Reader read = offset::add;
        return read.get(new Adjustment(input).read());
    }
}
