class PostTest {
    static int run() {
        int total = 1;
        do {
            try {
                throw new IllegalArgumentException();
            } catch (IllegalArgumentException ignored) {
                total += 2;
                continue;
            } finally {
                total *= 3;
            }
        } while (false);
        return total;
    }
}
