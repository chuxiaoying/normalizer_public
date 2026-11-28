class PostTest {
    static int run(int value) {
        int local = value;
        int count = 0;
        do { local = local + 2; count++; } while (count < 1);
        return local;
    }
}
