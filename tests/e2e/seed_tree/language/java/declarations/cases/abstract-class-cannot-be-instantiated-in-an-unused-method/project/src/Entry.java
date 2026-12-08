abstract class Target {}
class Entry {
    static int run() { return 7; }
    static Target unused() { return new Target(); }
}
