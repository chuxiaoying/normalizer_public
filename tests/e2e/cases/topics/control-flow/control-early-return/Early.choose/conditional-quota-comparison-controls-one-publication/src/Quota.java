import normalizer.intrinsics.N;

class Publisher {
    native boolean publish();
}

class Quota {
    static final Quota INSTANCE = new Quota(new Publisher());
    @N.External private final Publisher publisher;

    Quota(Publisher publisher) { this.publisher = publisher; }

    int assess(boolean urgent, int first, int second, int limit) {
        int reading = urgent ? first : second;
        if (reading == limit) {
            boolean ignored = publisher.publish();
            return 5;
        }
        return 5;
    }
}
