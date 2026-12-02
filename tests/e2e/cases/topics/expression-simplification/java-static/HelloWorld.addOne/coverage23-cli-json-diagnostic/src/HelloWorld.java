class HelloWorld { static native int service(int x); static int addOne(int value) { return service(value) + 301; } }
