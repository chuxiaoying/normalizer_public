import normalizer.intrinsics.N;
class Client {
    native int fetch(int value);
}
class Counter {
    @N.External Client client;

    int add(int value) {
        return client.fetch(value);
    }
}
class InstanceEntry {
    static final Counter INSTANCE = new Counter();
}
