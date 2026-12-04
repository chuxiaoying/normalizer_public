interface Reader { int get(int delta); }
class Receiver {
    final int base;
    Receiver(int base) { this.base = base; }
    int read(int delta) { return base + delta; }
}
class Quote {
    static int run(boolean primary, int delta) {
        if (primary) {
            Receiver receiver = new Receiver(2);
            Reader method = receiver::read;
            return method.get(delta);
        }
        {
            Receiver receiver = new Receiver(8);
            return receiver.read(delta);
        }
    }
}
