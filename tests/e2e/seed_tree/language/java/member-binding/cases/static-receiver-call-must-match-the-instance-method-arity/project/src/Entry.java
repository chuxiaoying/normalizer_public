final class Service {
    static final Service INSTANCE = new Service();
    int total(int count) { return count + 7; }
}
final class Entry {
    static int run() { return Service.INSTANCE.total(); }
}
