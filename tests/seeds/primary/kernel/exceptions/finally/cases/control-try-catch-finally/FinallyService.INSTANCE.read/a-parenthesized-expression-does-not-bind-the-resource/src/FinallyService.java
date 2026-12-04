class LocalResource implements AutoCloseable {
    int units;
    public void close() { units += 10; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean express) {
        final LocalResource lease = new LocalResource();
        try ((lease)) {
            lease.units = express ? 3 : 5;
        }
        return lease.units;
    }
}
