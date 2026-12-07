class Box<T> {
    final T value;
    Box(T value) throws RuntimeException { this.value = value; }
}

class Demo {
    static int run(int x) { try { return x; } catch (RuntimeException unused) { return 7; } }
}
