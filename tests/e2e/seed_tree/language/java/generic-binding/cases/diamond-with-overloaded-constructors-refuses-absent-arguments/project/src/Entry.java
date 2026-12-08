final class Box<T> {
    final T label;
    Box(T label) { this.label = label; }
    Box(T label, int priority) { this.label = label; }
}
final class Entry {
    static int run() {
        Box<String> box = new Box<>();
        return 7;
    }
}
