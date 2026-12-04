class PostTest {
    static int run(boolean again, int value) {
        if (again) return 0;
        int local = value;
        do { local = local + 2; } while (again);
        return local;
    }
}
