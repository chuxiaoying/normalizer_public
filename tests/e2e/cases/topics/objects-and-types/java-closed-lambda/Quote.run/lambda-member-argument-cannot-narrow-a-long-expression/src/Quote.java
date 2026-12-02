interface Calculation {
    int apply(int value);
}

class Receiver {
    int read(int value) { return value * 2; }
}

class Quote {
    static int run(int input) {
        Receiver receiver = new Receiver();
        Calculation callback = value -> receiver.read(value + 2147483648L);
        return callback.apply(input);
    }
}
