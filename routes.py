from app import app, bcrypt, db
from flask import render_template, request, flash, session, redirect, url_for, jsonify, abort, send_from_directory
from model import User, Family, Person
from sqlalchemy import func, asc, desc, or_, exc
from sqlalchemy.exc import IntegrityError
from flask_login import login_required, current_user, login_user, logout_user
from api import api_bp
from io import BytesIO
from psycopg2.errors import UniqueViolation
import os
import pandas as pd



# Register the API blueprint
app.register_blueprint(api_bp)

@app.errorhandler(exc.SQLAlchemyError)
def handle_db_exceptions(error):
    #log the error:
    app.logger.error(error)
    db.session.rollback()
    
    return f'{error}'
# Error Handlers
@app.errorhandler(IntegrityError)
def handle_integrity_error(error):
    db.session.rollback()
    if isinstance(error.orig, UniqueViolation):
        flash('GAGAL MENAMBHAKAN DATA. Data sudah terdaftar!', 'error')
    else:
        flash('Database error occurred!', 'error')
    return redirect(request.url)

# Routes
@app.route('/')
def index():
    return render_template('index.html')

@app.route('/login', methods=['GET', 'POST'])
def login():
    if request.method == 'POST':
        username = request.form['username']
        password = request.form['password']
        
        user = User.query.filter_by(username=username).first()
        
        if user and bcrypt.check_password_hash(user.password, password):
            login_user(user)
            flash('Login successful!', 'success')
            session['username'] = username
            session['role'] = user.role
            return redirect(url_for('index'))
        else:
            flash('Invalid username or password!', 'error')
    
    return render_template('login.html')

@app.route('/logout')
def logout():
    logout_user()
    session.pop('username', None)
    flash('You have been logged out.', 'info')
    return redirect(url_for('index'))

@app.route('/hasil-data')
@login_required
def hasil_data():
    return render_template('hasil_data.html')

@app.route('/input-data')
@login_required
def input_data():
    return render_template('input_data.html')

@app.route('/manual-input', methods=['GET', 'POST'])
@login_required
def manual_input():
    if request.method == 'POST':
        data = request.form.to_dict()
        
        if data['rw'] == '':
            flash('RW Harus Terisi!', 'error')
            return redirect(request.url)
            
        if data['kk'] == '':
            flash('KK Harus Terisi!', 'error')
            return redirect(request.url)
        
        temp_family = Family(
            kk=data['kk'],
            address=data['alamat'],
            rt=str(data['rt']).zfill(2),
            rw=str(data['rw']).zfill(2),
            kb=data['kb'],
        )
        if data['hamil'] == 'ya':
            temp_family.status_hamil = True
        
        db.session.add(temp_family)
        db.session.flush()  # Ensures the family is added so Person can reference it
        
        # Step 2: Add person to that family
        family_members = []

        if data['kepala-nama'] and data['kepala-nik'] and data['kepala-dob']:
            kepala = Person(
                name=data['kepala-nama'],
                nik=data['kepala-nik'],
                dob=data['kepala-dob'],
                gender=data['kepala-gender'],
                status='Kepala Keluarga',
                family_id=data['kk'],  # safe now that family is inserted
                disability=data['kepala-disability'],
                pendidikan=data['kepala-pendidikan']
            )
            family_members.append(kepala)

        if data['istri-nama'] and data['istri-nik'] and data['istri-dob']:
            istri = Person(
                name=data['istri-nama'],
                nik=data['istri-nik'],
                dob=data['istri-dob'],
                gender=data['istri-gender'],
                status='Istri',
                family_id=data['kk'],  # safe now that family is inserted
                disability=data['istri-disability'],
                pendidikan=data['istri-pendidikan']
            )
            family_members.append(istri)
            
        for i in range(1, 6):
            if data.get(f'anggota{i}-nama') and data.get(f'anggota{i}-nik') and data.get(f'anggota{i}-dob'):
                anak = Person(
                    name=data[f'anggota{i}-nama'],
                    nik=data[f'anggota{i}-nik'],
                    dob=data[f'anggota{i}-dob'],
                    gender=data[f'anggota{i}-gender'],
                    status='Anak',
                    family_id=data['kk'],  # safe now that family is inserted
                    disability=data[f'anggota{i}-disability'],
                    pendidikan=data[f'anggota{i}-pendidikan']
                )
                family_members.append(anak)

        for i in family_members:
            if i.disability:
                temp_family.disability = True
            if i.pendidikan == 'Putus Sekolah':
                temp_family.putus_sekolah = True
        
        db.session.add_all(family_members)
        db.session.commit()
        flash('Data saved successfully!', 'success')
        return redirect(url_for('input_data'))
    
    return render_template('manual_input.html')

@app.route('/excel-upload', methods=['GET', 'POST'])
def excel_upload():
    
    if request.method == 'POST':
        if 'file' not in request.files:
            flash('No file selected!', 'error')
            return redirect(request.url)
        
        file = request.files['file']
        if file.filename == '':
            flash('No file selected!', 'error')
            return redirect(request.url)
        
        if file and file.filename.endswith(('.xlsx', '.xls')):
            # Read Excel from uploaded file (BytesIO for in-memory)
            df = pd.read_excel(BytesIO(file.read()), header=None)  # no header assumed
            # Extract column C (index 2), rows 2-55 (index 1 to 54)
            df = df.iloc[1:55, 2]  # Note: pandas is 0-indexed
            
            rw, rt, alamat, kk, kb, hamil = df[1], df[2], df[3], df[4], df[53], df[54]
            
            if pd.isna(rw):
                flash('RW Harus Terisi!', 'error')
                return redirect(request.url)
            
            if pd.isna(kk):
                flash('KK Harus Terisi!', 'error')
                return redirect(request.url)
            
            if pd.isna(kb):
                flash('KB Harus Terisi!', 'error')
                return redirect(request.url)
            
            if pd.isna(hamil):
                flash('Hamil Harus Terisi!', 'error')
                return redirect(request.url)

            temp_family = Family(
                kk=kk,
                address=alamat,
                rt=str(rt).zfill(2),
                rw=str(rw).zfill(2),
                kb=kb,
            )
            if hamil == 'Ya':
                temp_family.status_hamil = True
            
            db.session.add(temp_family)
            db.session.flush()  # Ensures the family is added so Person can reference it
            
            # Step 2: Add persons to that family
            family_members = []
            
            data = data = [df.iloc[i:i+6].values.tolist() for i in range(4, 52, 6)]
            for i, d in enumerate(data):
                tidak_terisi = any(pd.isna(item) for item in d)
                terisi = any(not pd.isna(item) for item in d)

                if terisi and tidak_terisi:
                    if i == 0: ## JIka kepala Keluarga
                        flash("DATA GAGAL DI-INPUT! Data Kepala Keluarga Harus Lengkap", 'error')
                        return redirect(request.url)
                    if i == 1: ## Jika istri
                        flash("DATA GAGAL DI-INPUT! Data Istri Harus Lengkap", 'error')
                        return redirect(request.url)
                    flash(f'DATA GAGAL DI-INPUT! Data Anggota Keluarga ke-{i+1} Harus Lengkap', 'error')
                    return redirect(request.url)
                if tidak_terisi:continue
                    
                person = Person(
                    name=d[0],
                    nik=d[1],
                    dob=d[2],
                    # gender=random.choice(['Laki-laki', 'Perempuan']),
                    disability=d[4],
                    pendidikan=d[5],
                    family_id=kk  # safe now that family is inserted
                )
                if d[3] == 'Laki' or d[3] == 'L':
                    person.gender = 'Laki-laki'
                else:
                    person.gender = 'Perempuan'
                
                
                if i == 0: ## Jika Kepala keluarga
                    person.status = 'Kepala Keluarga'
                if i ==1: ## Jika Istri
                    person.status = 'Istri'
                if person.disability:
                    temp_family.disability = True
                if person.pendidikan == 'Tidak Sekolah':
                    temp_family.putus_sekolah = True
                
                db.session.add(person)
                family_members.append(person)
            
            db.session.flush()
            db.session.commit()
            flash(f'{len(family_members)} Data berhasil di-input!', 'success')
            return redirect(url_for('input_data'))
            
        else:
            flash('Please upload a valid Excel file (.xlsx or .xls)', 'error')
    
    return render_template('excel_upload.html')

# Dynamic pages for the 12 buttons
@app.route('/page/<int:page_num>')
@login_required
def dynamic_page(page_num):
    if page_num < 0 or page_num > 12:
        flash('Page not found!', 'error')
        return redirect(url_for('hasil_data'))

    return render_template(f'page{page_num}.html', page_num=page_num)

@app.route('/update-person/<int:id>', methods=['GET', 'POST'])
@login_required
def update_person(id):
    person = Person.query.get_or_404(id)
    if request.method == 'POST':
        # Update person details
        person.name = request.form.get('name')
        person.nik = request.form.get('nik')
        person.dob = request.form.get('dob')
        person.gender = request.form.get('gender')
        person.disability = request.form.get('disability')
        person.pendidikan = request.form.get('pendidikan')
        person.status = request.form.get('hubungan')
        db.session.commit()
        flash('Person updated successfully!', 'success')
        return redirect(url_for('dynamic_page', page_num=0))
    return render_template('update_person.html', person=person)

@app.route('/delete-person/<int:id>', methods=['DELETE'])
@login_required
def delete_person(id):
    person = Person.query.get_or_404(id)
    db.session.delete(person)
    db.session.commit()
    
    
    
    return '', 204

@app.route('/update-family/<int:id>', methods=['GET', 'POST'])
@login_required
def update_family(id):
    family = Family.query.get_or_404(id)
    head = Person.query.filter_by(family_id=family.kk, status='Kepala Keluarga').first()
    if request.method == 'POST':
        family.kk = request.form.get('kk')
        family.address = request.form.get('alamat')
        family.rt = request.form.get('rt', 0).zfill(2)
        family.rw = request.form.get('rw', 0).zfill(2)
        family.kb = request.form.get('kb')
        family.status_hamil = True if request.form.get('status_hamil') == "ya" else False

        db.session.commit()
        flash('Family updated successfully!', 'success')
        return redirect(url_for('dynamic_page', page_num=0))
    return render_template('update_family.html', family=family, head=head)

@app.route('/delete-family/<int:id>', methods=['DELETE'])
@login_required
def delete_family(id):
    family = Family.query.get_or_404(id)
    persons = Person.query.filter_by(family_id=family.kk).all()
    for person in persons:
        db.session.delete(person)
    db.session.delete(family)
    db.session.commit()
    return '', 204

@app.route('/download/<filename>')
def download_file(filename):
    folder_path = os.path.join(app.root_path, 'file')
    try:
        return send_from_directory(folder_path, filename, as_attachment=True)
    except FileNotFoundError:
        abort(404)