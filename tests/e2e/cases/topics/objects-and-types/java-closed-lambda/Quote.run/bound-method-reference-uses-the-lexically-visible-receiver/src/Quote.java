interface Reader { int get(); }
class Receiver {
    final int value;
    Receiver(int value) { this.value = value; }
    int read() { return value; }
}
class Quote {
    static int run(boolean active) {
        int base = 4;
        if (active) {
            Receiver receiver = new Receiver(7);
            base = receiver.read();
        }
        Receiver receiver = new Receiver(base);
        Reader reader = receiver::read;
        return reader.get();
    }
}
