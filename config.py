class Config:
    # Basic Flask Configuration
    SECRET_KEY = "Norch1605"
    
    # PostgreSQL Database Configuration
    # SQLALCHEMY_DATABASE_URI = 'postgresql://Key:Ra_sy6a7e2@localhost/RDK'
    # SQLALCHEMY_DATABASE_URI = 'postgresql://key:Ra_sy6a7e2@157.173.219.12:5432/rdk'
    # SQLALCHEMY_DATABASE_URI = 'postgresql://azriel:Ra_sy6a7e2*@31.97.67.106:5432/demo'
    SQLALCHEMY_DATABASE_URI = 'postgresql://azriel:Ra_sy6a7e2*@31.97.67.106:5432/RDK'
    SQLALCHEMY_TRACK_MODIFICATIONS = False
    
    # Session Configuration
    PERMANENT_SESSION_LIFETIME = 3600  # 1 hour

class DevelopmentConfig(Config):
    DEBUG = True
    SQLALCHEMY_ECHO = True  # Log SQL queries in development

class ProductionConfig(Config):
    DEBUG = False
    SQLALCHEMY_ECHO = False

class TestingConfig(Config):
    TESTING = True
    SQLALCHEMY_DATABASE_URI = 'sqlite:///:memory:'


