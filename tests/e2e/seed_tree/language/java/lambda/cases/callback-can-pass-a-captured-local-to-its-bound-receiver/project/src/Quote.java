interface Calculation { int apply(int value); }
class Receiver {
    int read(int value) { return value * 2; }
}
class Quote {
    static int run(int input, int offset) {
        Receiver receiver = new Receiver();
        Calculation callback = value -> receiver.read(offset);
        return callback.apply(input);
    }
}
