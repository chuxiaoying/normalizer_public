class Resource { public void close() {} }
final class Entry {
    static int run() {
        try (var selected = new Resource()) { return 0; }
    }
}
