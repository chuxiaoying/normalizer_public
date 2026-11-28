interface Reader { int get(int delta); }
class Receiver {
    int value;
    int read(int delta) { return this.value + delta; }
}
class Quote {
    static int run(int delta) {
        Receiver receiver;
        receiver = null;
        Reader reader = step -> receiver.read(step);
        return reader.get(delta);
    }
}
