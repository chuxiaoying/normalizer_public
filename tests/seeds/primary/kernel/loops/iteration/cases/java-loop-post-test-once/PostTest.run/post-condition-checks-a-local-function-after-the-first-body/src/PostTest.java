class PostTest { static boolean repeats(int value) { return value < 0; }
    static int run(int value) { int local = value; do { local = 7; } while (repeats(local)); return local; }
}
