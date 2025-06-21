class Config:
    # Basic Flask Configuration
    SECRET_KEY = "REDACTED"
    
    # PostgreSQL Database Configuration
    # SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    # SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    # SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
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


