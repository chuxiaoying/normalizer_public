class PostTest {
    static int run(boolean again, int value) {
        int local = value;
        do {
            if (again) return value;
            local = local + 2;
        } while (again);
        return local;
    }
}
