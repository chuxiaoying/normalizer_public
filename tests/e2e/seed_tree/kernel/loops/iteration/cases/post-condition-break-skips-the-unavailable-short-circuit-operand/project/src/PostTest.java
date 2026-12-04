class PostTest { static native boolean pending();
    static int run(int value, boolean leave) { int local = value; do { if (leave) break; local++; } while (leave && pending()); return local; }
}
