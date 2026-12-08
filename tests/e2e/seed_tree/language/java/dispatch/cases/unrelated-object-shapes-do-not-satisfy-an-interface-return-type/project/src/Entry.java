class Quote { int total; }
class Unrelated { int total; }
interface Store { Quote quote(); }
class Counter implements Store {
    public Unrelated quote() { return new Unrelated(); }
}
class Entry { static int run() { return 3; } }
