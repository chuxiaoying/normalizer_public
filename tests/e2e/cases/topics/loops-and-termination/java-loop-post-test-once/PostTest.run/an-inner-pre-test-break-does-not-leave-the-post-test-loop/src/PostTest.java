class PostTest {
    static int run(boolean enabled) {
        int count = 0;
        do {
            while (enabled) { count = 2; break; }
            count = count + 1;
        } while (false);
        return count;
    }
}
