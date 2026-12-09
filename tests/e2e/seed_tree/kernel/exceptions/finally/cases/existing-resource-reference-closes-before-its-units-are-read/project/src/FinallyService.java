class LocalResource {
    int units;
    public void close() { units += 10; }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean express) {
        final LocalResource lease = new LocalResource();
        try {
            lease.units = express ? 3 : 5;
        } finally {
            lease.close();
        }
        return lease.units;
    }
}
