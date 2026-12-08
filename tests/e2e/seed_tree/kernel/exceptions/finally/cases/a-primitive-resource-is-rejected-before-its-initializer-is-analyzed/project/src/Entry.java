final class Entry {
    static int run(int amount) {
        try (int value = amount) { return value; }
    }
}
