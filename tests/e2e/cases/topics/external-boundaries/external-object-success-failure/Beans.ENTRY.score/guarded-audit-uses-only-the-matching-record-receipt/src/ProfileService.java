import normalizer.intrinsics.N;

class Profile {
    int score;
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    int score(int accountId, boolean publish) {
        Profile previous = client.preview(accountId);
        Profile selected = client.fetch(accountId);
        if (publish) client.audit(selected.score - selected.score);
        return previous.score;
    }
}

class ProfileClient {
    native Profile preview(int accountId);
    native Profile fetch(int accountId) throws ProfileUnavailable;
    native void audit(int difference);
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
