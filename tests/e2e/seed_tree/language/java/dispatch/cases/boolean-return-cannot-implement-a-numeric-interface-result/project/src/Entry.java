interface Store { int quote(); }
class Counter implements Store {
    public boolean quote() { return true; }
}
class Entry { static int run() { return 3; } }
