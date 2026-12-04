interface Reader { int get(int delta); }
class Receiver {
    int read(int delta) { return delta + 1; }
}
class Quote {
    static int run(int delta) {
        Receiver receiver = new Receiver();
        Reader reader = receiver::;
        return reader.get(delta);
    }
}
