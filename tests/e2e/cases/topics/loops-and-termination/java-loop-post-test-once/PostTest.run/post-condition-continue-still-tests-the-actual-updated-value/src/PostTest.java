class PostTest {
    static int run(boolean skip) {
        int local = 0;
        do { if (skip) continue; local = local + 3; } while (local < 0);
        return local;
    }
}
