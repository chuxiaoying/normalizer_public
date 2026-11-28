class PostTest {
    static int run(boolean again, int value) {
        int local = value;
        do { local = local + 2; } while (again);
        return local;
    }
}
